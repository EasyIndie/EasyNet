#import <Foundation/Foundation.h>
#import <NetworkExtension/NetworkExtension.h>
#import <SystemExtensions/SystemExtensions.h>
#import <os/log.h>

static NSString *const kProviderBundleID = @"com.easynet.app.tunnel";
static NSString *const kHostName = @"macos-ne";

static dispatch_queue_t ne_queue(void) {
    static dispatch_queue_t queue;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        queue = dispatch_queue_create("com.easynet.app.ne", DISPATCH_QUEUE_SERIAL);
    });
    return queue;
}

static void log_line(NSString *message) {
    NSLog(@"EasyNetNE %@", message);
}

static BOOL wait_semaphore(dispatch_semaphore_t sem, NSTimeInterval seconds) {
    return dispatch_semaphore_wait(
        sem,
        dispatch_time(DISPATCH_TIME_NOW, (int64_t)(seconds * NSEC_PER_SEC))
    ) == 0;
}

@interface EasyNetActivationWaiter : NSObject <OSSystemExtensionRequestDelegate>
@property (nonatomic, strong) dispatch_semaphore_t semaphore;
@property (nonatomic, assign) BOOL finished;
@property (nonatomic, assign) BOOL succeeded;
@property (nonatomic, assign) BOOL needsApproval;
@property (nonatomic, copy) NSString *errorText;
@end

@implementation EasyNetActivationWaiter
- (instancetype)init {
    self = [super init];
    if (self) {
        _semaphore = dispatch_semaphore_create(0);
    }
    return self;
}

- (OSSystemExtensionReplacementAction)request:(OSSystemExtensionRequest *)request
                 actionForReplacingExtension:(OSSystemExtensionProperties *)existing
                               withExtension:(OSSystemExtensionProperties *)ext {
    log_line(@"system extension replacement requested");
    return OSSystemExtensionReplacementActionReplace;
}

- (void)requestNeedsUserApproval:(OSSystemExtensionRequest *)request {
    log_line(@"system extension requires user approval");
    self.needsApproval = YES;
    self.finished = YES;
    self.succeeded = NO;
    dispatch_semaphore_signal(self.semaphore);
}

- (void)request:(OSSystemExtensionRequest *)request
    didFinishWithResult:(OSSystemExtensionRequestResult)result {
    log_line([NSString stringWithFormat:@"system extension activated result=%ld", (long)result]);
    self.finished = YES;
    self.succeeded = YES;
    dispatch_semaphore_signal(self.semaphore);
}

- (void)request:(OSSystemExtensionRequest *)request didFailWithError:(NSError *)error {
    log_line([NSString stringWithFormat:@"system extension failed: %@", error.localizedDescription]);
    self.finished = YES;
    self.succeeded = NO;
    self.needsApproval = (error.code == OSSystemExtensionErrorAuthorizationRequired);
    self.errorText = error.localizedDescription;
    dispatch_semaphore_signal(self.semaphore);
}
@end

@interface EasyNetNE : NSObject
@property (nonatomic, strong) NETunnelProviderManager *manager;
@property (nonatomic, copy) NSString *status;
@property (nonatomic, copy) NSString *detail;
@property (nonatomic, copy) NSString *serverID;
@property (nonatomic, assign) BOOL attempting;
@property (nonatomic, strong) NSDate *attemptStartedAt;
@property (nonatomic, assign) BOOL extensionReady;
@property (nonatomic, strong) EasyNetActivationWaiter *activationWaiter;
@property (nonatomic, strong) id statusObserver;
- (NSString *)trafficLocked;
- (BOOL)freshOnDemandEnabledLocked;
- (NSString *)onDemandLocked;
- (NSString *)setOnDemandLocked:(BOOL)enabled;
@end

@implementation EasyNetNE

+ (instancetype)shared {
    static EasyNetNE *instance;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        instance = [[EasyNetNE alloc] init];
    });
    return instance;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        _status = @"disconnected";
        _detail = @"VPN idle";
        _statusObserver = [[NSNotificationCenter defaultCenter]
            addObserverForName:NEVPNStatusDidChangeNotification
                        object:nil
                         queue:nil
                    usingBlock:^(__unused NSNotification *note) {
                        dispatch_async(ne_queue(), ^{
                            [self refreshStatusLocked];
                        });
                    }];
    }
    return self;
}

- (void)loadManagerLocked {
    __block NSArray<NETunnelProviderManager *> *managers = nil;
    __block NSError *loadError = nil;
    dispatch_semaphore_t sem = dispatch_semaphore_create(0);
    [NETunnelProviderManager loadAllFromPreferencesWithCompletionHandler:^(
        NSArray<NETunnelProviderManager *> *loaded,
        NSError *error
    ) {
        managers = loaded;
        loadError = error;
        dispatch_semaphore_signal(sem);
    }];
    if (!wait_semaphore(sem, 15.0)) {
        loadError = [NSError errorWithDomain:@"EasyNet" code:10 userInfo:@{
            NSLocalizedDescriptionKey: @"timed out loading VPN preferences",
        }];
    }
    if (loadError) {
        log_line([NSString stringWithFormat:@"load preferences failed: %@", loadError.localizedDescription]);
        self.detail = [NSString stringWithFormat:@"load preferences failed: %@", loadError.localizedDescription];
        if (!self.manager) {
            self.manager = [[NETunnelProviderManager alloc] init];
        }
        return;
    }
    for (NETunnelProviderManager *manager in managers) {
        NETunnelProviderProtocol *proto = (NETunnelProviderProtocol *)manager.protocolConfiguration;
        if ([proto isKindOfClass:[NETunnelProviderProtocol class]] &&
            [proto.providerBundleIdentifier isEqualToString:kProviderBundleID]) {
            self.manager = manager;
            if ([proto.providerConfiguration[@"server"] isKindOfClass:[NSString class]]) {
                self.serverID = proto.providerConfiguration[@"server"];
            }
            return;
        }
    }
    self.manager = [[NETunnelProviderManager alloc] init];
}

- (NSString *)detailForStatus:(NEVPNStatus)status {
    switch (status) {
        case NEVPNStatusConnected:
            return @"Packet Tunnel connected";
        case NEVPNStatusConnecting:
        case NEVPNStatusReasserting:
            return @"Packet Tunnel connecting";
        case NEVPNStatusDisconnecting:
            return @"Packet Tunnel disconnecting";
        case NEVPNStatusInvalid:
            return @"Packet Tunnel invalid";
        case NEVPNStatusDisconnected:
        default:
            return @"Packet Tunnel disconnected";
    }
}

- (NSError *)fetchLastDisconnectErrorLocked {
    if (!self.manager) {
        return nil;
    }
    __block NSError *result = nil;
    dispatch_semaphore_t sem = dispatch_semaphore_create(0);
    [self.manager.connection fetchLastDisconnectErrorWithCompletionHandler:^(NSError *error) {
        result = error;
        dispatch_semaphore_signal(sem);
    }];
    if (!wait_semaphore(sem, 1.5)) {
        return nil;
    }
    return result;
}

- (void)refreshStatusLocked {
    if (!self.manager) {
        return;
    }
    NEVPNStatus raw = self.manager.connection.status;
    if (raw == NEVPNStatusConnected) {
        self.attempting = NO;
        self.status = @"connected";
        self.detail = [self detailForStatus:raw];
        return;
    }
    if (raw == NEVPNStatusConnecting || raw == NEVPNStatusReasserting) {
        self.status = @"connecting";
        self.detail = [self detailForStatus:raw];
        return;
    }
    if (raw == NEVPNStatusDisconnecting) {
        self.status = @"disconnecting";
        self.detail = [self detailForStatus:raw];
        return;
    }
    if (self.attempting) {
        NSTimeInterval elapsed = self.attemptStartedAt
            ? [[NSDate date] timeIntervalSinceDate:self.attemptStartedAt]
            : 0;
        if (elapsed < 3.0) {
            self.status = @"connecting";
            self.detail = @"waiting for Packet Tunnel to start";
            return;
        }
        self.attempting = NO;
        NSError *error = [self fetchLastDisconnectErrorLocked];
        self.status = @"error";
        self.detail = error
            ? [NSString stringWithFormat:@"VPN tunnel failed: %@", error.localizedDescription]
            : @"VPN tunnel stopped unexpectedly";
        self.serverID = nil;
        return;
    }
    self.status = @"disconnected";
    self.detail = [self detailForStatus:raw];
}

- (BOOL)activateExtensionLocked {
    if (self.extensionReady) {
        return YES;
    }
    EasyNetActivationWaiter *waiter = [[EasyNetActivationWaiter alloc] init];
    self.activationWaiter = waiter;
    OSSystemExtensionRequest *request = [OSSystemExtensionRequest
        activationRequestForExtension:kProviderBundleID
                                queue:dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0)];
    request.delegate = waiter;
    [[OSSystemExtensionManager sharedManager] submitRequest:request];
    BOOL finished = wait_semaphore(waiter.semaphore, 20.0);
    if (!finished) {
        self.status = @"error";
        self.detail = @"Timed out waiting for system extension activation. Allow EasyNet in System Settings > Privacy & Security, then try again.";
        return NO;
    }
    if (waiter.succeeded) {
        self.extensionReady = YES;
        return YES;
    }
    self.status = @"error";
    if (waiter.needsApproval) {
        self.detail = @"Allow the EasyNet system extension in System Settings > Privacy & Security (or click Allow in the system prompt), then try connecting again.";
    } else {
        self.detail = waiter.errorText.length
            ? [NSString stringWithFormat:@"cannot activate system extension: %@", waiter.errorText]
            : @"cannot activate system extension";
    }
    return NO;
}

- (NSString *)jsonLocked {
    NSDictionary *payload = @{
        @"status": self.status ?: @"disconnected",
        @"mode": @"tun",
        @"host": kHostName,
        @"detail": self.detail ?: @"",
        @"server": self.serverID ?: [NSNull null],
        @"root": @NO,
    };
    NSData *data = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
    if (!data) {
        return @"{\"status\":\"error\",\"mode\":\"tun\",\"host\":\"macos-ne\",\"detail\":\"json encode failed\",\"server\":null,\"root\":false}";
    }
    return [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
}

- (BOOL)saveAndLoadLocked {
    __block NSError *saveError = nil;
    dispatch_semaphore_t saveSem = dispatch_semaphore_create(0);
    [self.manager saveToPreferencesWithCompletionHandler:^(NSError *error) {
        saveError = error;
        dispatch_semaphore_signal(saveSem);
    }];
    if (!wait_semaphore(saveSem, 15.0)) {
        saveError = [NSError errorWithDomain:@"EasyNet" code:11 userInfo:@{
            NSLocalizedDescriptionKey: @"timed out saving VPN preferences",
        }];
    }
    if (saveError) {
        self.status = @"error";
        self.detail = saveError.localizedDescription;
        self.serverID = nil;
        return NO;
    }
    __block NSError *loadError = nil;
    dispatch_semaphore_t loadSem = dispatch_semaphore_create(0);
    [self.manager loadFromPreferencesWithCompletionHandler:^(NSError *error) {
        loadError = error;
        dispatch_semaphore_signal(loadSem);
    }];
    if (!wait_semaphore(loadSem, 15.0)) {
        loadError = [NSError errorWithDomain:@"EasyNet" code:12 userInfo:@{
            NSLocalizedDescriptionKey: @"timed out reloading VPN preferences",
        }];
    }
    if (loadError) {
        self.status = @"error";
        self.detail = loadError.localizedDescription;
        self.serverID = nil;
        return NO;
    }
    return YES;
}

- (NSString *)startLocked:(NSString *)config server:(NSString *)server ruleSets:(NSDictionary *)ruleSets {
    if (![self activateExtensionLocked]) {
        return [self jsonLocked];
    }
    if (!self.manager) {
        [self loadManagerLocked];
    }
    if (!self.manager) {
        self.status = @"error";
        self.detail = @"cannot create VPN manager";
        return [self jsonLocked];
    }
    NEVPNStatus current = self.manager.connection.status;
    if (current != NEVPNStatusDisconnected && current != NEVPNStatusInvalid) {
        self.attempting = NO;
        [self.manager.connection stopVPNTunnel];
        NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:5.0];
        while ([[NSDate date] compare:deadline] == NSOrderedAscending) {
            NEVPNStatus state = self.manager.connection.status;
            if (state == NEVPNStatusDisconnected || state == NEVPNStatusInvalid) {
                break;
            }
            [NSThread sleepForTimeInterval:0.1];
        }
        current = self.manager.connection.status;
        if (current != NEVPNStatusDisconnected && current != NEVPNStatusInvalid) {
            self.status = @"error";
            self.detail = @"could not stop the previous VPN connection before switching servers";
            self.serverID = nil;
            return [self jsonLocked];
        }
        self.serverID = nil;
    }
    NETunnelProviderProtocol *proto = [[NETunnelProviderProtocol alloc] init];
    proto.providerBundleIdentifier = kProviderBundleID;
    proto.serverAddress = @"EasyNet";
    proto.providerConfiguration = @{
        @"configContent": config ?: @"",
        @"server": server ?: @"",
        @"ruleSets": ruleSets ?: @{},
    };
    BOOL onDemandEnabled = self.manager.isOnDemandEnabled;
    NSArray<NEOnDemandRule *> *onDemandRules = self.manager.onDemandRules;
    self.manager.protocolConfiguration = proto;
    self.manager.localizedDescription = @"EasyNet";
    self.manager.enabled = YES;
    self.manager.onDemandEnabled = onDemandEnabled;
    if (onDemandEnabled) {
        self.manager.onDemandRules = onDemandRules.count > 0 ? onDemandRules : @[[NEOnDemandRuleConnect new]];
    }
    if (![self saveAndLoadLocked]) {
        return [self jsonLocked];
    }
    self.serverID = server;
    NSError *startError = nil;
    BOOL started = [self.manager.connection startVPNTunnelAndReturnError:&startError];
    if (!started) {
        self.status = @"error";
        self.detail = startError
            ? [NSString stringWithFormat:@"startVPNTunnel failed: %@", startError.localizedDescription]
            : @"startVPNTunnel failed";
        self.serverID = nil;
        self.attempting = NO;
        return [self jsonLocked];
    }
    self.attempting = YES;
    self.attemptStartedAt = [NSDate date];
    self.status = @"connecting";
    self.detail = @"startVPNTunnel called";
    return [self jsonLocked];
}

- (NSString *)stopLocked {
    self.attempting = NO;
    if (self.manager) {
        NEVPNStatus current = self.manager.connection.status;
        if (current != NEVPNStatusDisconnected && current != NEVPNStatusInvalid) {
            [self.manager.connection stopVPNTunnel];
            NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:4.0];
            while ([[NSDate date] compare:deadline] == NSOrderedAscending) {
                NEVPNStatus state = self.manager.connection.status;
                if (state == NEVPNStatusDisconnected || state == NEVPNStatusInvalid) {
                    break;
                }
                [NSThread sleepForTimeInterval:0.1];
            }
        }
    }
    if (self.manager) {
        NETunnelProviderProtocol *proto = (NETunnelProviderProtocol *)self.manager.protocolConfiguration;
        if ([proto isKindOfClass:[NETunnelProviderProtocol class]] &&
            [proto.providerBundleIdentifier isEqualToString:kProviderBundleID] &&
            [proto.providerConfiguration[@"server"] isKindOfClass:[NSString class]]) {
            self.serverID = proto.providerConfiguration[@"server"];
        }
    }
    // On-demand may reconnect immediately after stopVPNTunnel; report the
    // actual connection state instead of forcing "disconnected".
    [self refreshStatusLocked];
    return [self jsonLocked];
}

- (NSString *)payloadLocked {
    [self refreshStatusLocked];
    return [self jsonLocked];
}

- (NSString *)trafficLocked {
    NSString *unavailable = @"{\"available\":false,\"uplink\":0,\"downlink\":0,\"uplink_total\":0,\"downlink_total\":0}";
    if (!self.manager || self.manager.connection.status != NEVPNStatusConnected) {
        return unavailable;
    }
    id connection = self.manager.connection;
    if (![connection isKindOfClass:[NETunnelProviderSession class]]) {
        return unavailable;
    }
    NETunnelProviderSession *session = (NETunnelProviderSession *)connection;
    __block NSData *responseData = nil;
    dispatch_semaphore_t sem = dispatch_semaphore_create(0);
    NSError *sendError = nil;
    BOOL sent = [session sendProviderMessage:[@"traffic" dataUsingEncoding:NSUTF8StringEncoding]
                                 returnError:&sendError
                             responseHandler:^(NSData * _Nullable response) {
                                 responseData = response;
                                 dispatch_semaphore_signal(sem);
                             }];
    if (!sent) {
        return unavailable;
    }
    if (dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(2 * NSEC_PER_SEC))) != 0) {
        return unavailable;
    }
    if (!responseData) {
        return unavailable;
    }
    NSString *text = [[NSString alloc] initWithData:responseData encoding:NSUTF8StringEncoding];
    return text.length > 0 ? text : unavailable;
}

- (BOOL)freshOnDemandEnabledLocked {
    if (!self.manager) {
        [self loadManagerLocked];
    }
    __block BOOL enabled = self.manager ? self.manager.isOnDemandEnabled : NO;
    __block BOOL found = NO;
    dispatch_semaphore_t sem = dispatch_semaphore_create(0);
    [NETunnelProviderManager loadAllFromPreferencesWithCompletionHandler:^(
        NSArray<NETunnelProviderManager *> *managers,
        NSError *error
    ) {
        if (!error) {
            for (NETunnelProviderManager *manager in managers) {
                NETunnelProviderProtocol *proto = (NETunnelProviderProtocol *)manager.protocolConfiguration;
                if ([proto isKindOfClass:[NETunnelProviderProtocol class]] &&
                    [proto.providerBundleIdentifier isEqualToString:kProviderBundleID]) {
                    enabled = manager.isOnDemandEnabled;
                    found = YES;
                    break;
                }
            }
        }
        dispatch_semaphore_signal(sem);
    }];
    if (!wait_semaphore(sem, 5.0) || !found) {
        return self.manager ? self.manager.isOnDemandEnabled : NO;
    }
    return enabled;
}

- (NSString *)onDemandJsonLocked {
    BOOL enabled = [self freshOnDemandEnabledLocked];
    NSDictionary *payload = @{
        @"supported": @YES,
        @"enabled": @(enabled),
    };
    NSData *data = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
    if (!data) {
        return @"{\"supported\":true,\"enabled\":false}";
    }
    return [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
}

- (NSString *)onDemandLocked {
    if (!self.manager) {
        [self loadManagerLocked];
    }
    return [self onDemandJsonLocked];
}

- (NSString *)setOnDemandLocked:(BOOL)enabled {
    if (!self.manager) {
        [self loadManagerLocked];
    }
    NETunnelProviderProtocol *proto = (NETunnelProviderProtocol *)self.manager.protocolConfiguration;
    if (!self.manager ||
        ![proto isKindOfClass:[NETunnelProviderProtocol class]] ||
        ![proto.providerBundleIdentifier isEqualToString:kProviderBundleID]) {
        return @"{\"supported\":true,\"enabled\":false,\"error\":\"connect once first to save VPN configuration\"}";
    }
    self.manager.onDemandEnabled = enabled;
    self.manager.onDemandRules = enabled ? @[[NEOnDemandRuleConnect new]] : nil;
    if (![self saveAndLoadLocked]) {
        return @"{\"supported\":true,\"enabled\":false,\"error\":\"cannot save VPN preferences\"}";
    }
    return [self onDemandJsonLocked];
}

@end

static char *copy_string(NSString *string) {
    if (!string) {
        return NULL;
    }
    const char *utf8 = string.UTF8String;
    return utf8 ? strdup(utf8) : NULL;
}

void easynet_ne_initialize(void) {
    dispatch_async(ne_queue(), ^{
        EasyNetNE *ne = [EasyNetNE shared];
        [ne loadManagerLocked];
        [ne refreshStatusLocked];
    });
}

char *easynet_ne_payload(void) {
    __block NSString *json = nil;
    dispatch_sync(ne_queue(), ^{
        json = [[EasyNetNE shared] payloadLocked];
    });
    return copy_string(json);
}

char *easynet_ne_start(const char *config, const char *server, const char *rule_sets_json) {
    NSString *configString = config ? [NSString stringWithUTF8String:config] : @"";
    NSString *serverString = server ? [NSString stringWithUTF8String:server] : @"";
    NSDictionary *ruleSets = @{};
    if (rule_sets_json && rule_sets_json[0] != '\0') {
        NSData *data = [[NSString stringWithUTF8String:rule_sets_json] dataUsingEncoding:NSUTF8StringEncoding];
        id parsed = data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:nil] : nil;
        if ([parsed isKindOfClass:[NSDictionary class]]) {
            ruleSets = (NSDictionary *)parsed;
        }
    }
    __block NSString *json = nil;
    dispatch_sync(ne_queue(), ^{
        json = [[EasyNetNE shared] startLocked:configString server:serverString ruleSets:ruleSets];
    });
    return copy_string(json);
}

char *easynet_ne_traffic(void) {
    __block NSString *json = nil;
    dispatch_sync(ne_queue(), ^{
        json = [[EasyNetNE shared] trafficLocked];
    });
    return copy_string(json);
}

char *easynet_ne_on_demand(void) {
    __block NSString *json = nil;
    dispatch_sync(ne_queue(), ^{
        json = [[EasyNetNE shared] onDemandLocked];
    });
    return copy_string(json);
}

char *easynet_ne_set_on_demand(int enabled) {
    __block NSString *json = nil;
    dispatch_sync(ne_queue(), ^{
        json = [[EasyNetNE shared] setOnDemandLocked:enabled ? YES : NO];
    });
    return copy_string(json);
}

char *easynet_ne_stop(void) {
    __block NSString *json = nil;
    dispatch_sync(ne_queue(), ^{
        json = [[EasyNetNE shared] stopLocked];
    });
    return copy_string(json);
}

void easynet_ne_free(char *value) {
    free(value);
}
