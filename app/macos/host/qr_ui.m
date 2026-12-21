#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <CoreImage/CoreImage.h>
#import <CoreMedia/CoreMedia.h>
#import <Foundation/Foundation.h>

static char *qr_json(BOOL ok, NSString *text, NSString *error) {
    NSDictionary *payload = ok
        ? @{@"ok": @YES, @"text": text ?: @""}
        : @{@"ok": @NO, @"error": (error.length ? error : @"无法扫描二维码")};
    NSData *data = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
    if (!data) return strdup("{\"ok\":false,\"error\":\"json encode failed\"}");
    NSString *json = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    return json ? strdup(json.UTF8String) : strdup("{\"ok\":false,\"error\":\"json encode failed\"}");
}

@interface EasyNetQRWindow : NSWindow
@property (nonatomic, copy) dispatch_block_t onCancel;
@end

@implementation EasyNetQRWindow
- (void)cancelOperation:(id)sender {
    (void)sender;
    if (self.onCancel) self.onCancel();
}
@end

@interface EasyNetQRPreviewView : NSView
@end

@implementation EasyNetQRPreviewView
- (void)layout {
    [super layout];
    for (CALayer *layer in self.layer.sublayers) {
        layer.frame = self.bounds;
    }
}
@end

@interface EasyNetQRController : NSObject <NSWindowDelegate, AVCaptureVideoDataOutputSampleBufferDelegate>
@property (nonatomic, strong) AVCaptureSession *session;
@property (nonatomic, strong) AVCaptureVideoPreviewLayer *previewLayer;
@property (nonatomic, strong) EasyNetQRWindow *window;
@property (nonatomic, strong) CIDetector *detector;
@property (nonatomic, strong) dispatch_queue_t frameQueue;
@property (nonatomic, assign) BOOL finished;
@property (nonatomic, assign) BOOL success;
@property (nonatomic, copy) NSString *resultText;
@property (nonatomic, copy) NSString *errorMessage;
@end

@implementation EasyNetQRController

- (instancetype)init {
    self = [super init];
    if (self) {
        _session = [[AVCaptureSession alloc] init];
        _detector = [CIDetector detectorOfType:CIDetectorTypeQRCode
                                       context:nil
                                       options:@{CIDetectorAccuracy: CIDetectorAccuracyHigh}];
        _frameQueue = dispatch_queue_create("com.easynet.macos.qr.frames", DISPATCH_QUEUE_SERIAL);
    }
    return self;
}

- (void)stopModal {
    EasyNetQRWindow *window = self.window;
    window.delegate = nil;
    [window orderOut:nil];
    [NSApp stopModalWithCode:0];
    NSEvent *event = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                        location:NSZeroPoint
                                   modifierFlags:0
                                       timestamp:0
                                    windowNumber:0
                                         context:nil
                                         subtype:0
                                           data1:0
                                           data2:0];
    [NSApp postEvent:event atStart:YES];
}

- (void)succeedWithText:(NSString *)text {
    if (self.finished) return;
    self.finished = YES;
    self.success = YES;
    self.resultText = text;
    [self.session stopRunning];
    [self stopModal];
}

- (void)cancel {
    if (self.finished) return;
    self.finished = YES;
    self.success = NO;
    self.errorMessage = @"已取消扫描二维码";
    [self.session stopRunning];
    [self stopModal];
}

- (void)failWithMessage:(NSString *)message {
    if (self.finished) return;
    self.finished = YES;
    self.success = NO;
    self.errorMessage = message;
    [self.session stopRunning];
    [self stopModal];
}

- (void)cancelButton {
    [self cancel];
}

- (void)windowWillClose:(NSNotification *)notification {
    (void)notification;
    [self cancel];
}

- (void)runAndReturnJSON:(char **)outResult {
    AVCaptureDevice *device = [AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeVideo];
    if (!device) {
        *outResult = qr_json(NO, nil, @"当前设备没有可用的摄像头");
        return;
    }
    NSError *inputError = nil;
    AVCaptureDeviceInput *input = [AVCaptureDeviceInput deviceInputWithDevice:device error:&inputError];
    if (!input || ![self.session canAddInput:input]) {
        *outResult = qr_json(NO, nil, inputError.localizedDescription ?: @"无法访问摄像头");
        return;
    }
    [self.session addInput:input];
    if ([self.session canSetSessionPreset:AVCaptureSessionPresetHigh]) {
        self.session.sessionPreset = AVCaptureSessionPresetHigh;
    }
    AVCaptureVideoDataOutput *output = [[AVCaptureVideoDataOutput alloc] init];
    output.alwaysDiscardsLateVideoFrames = YES;
    [output setSampleBufferDelegate:self queue:self.frameQueue];
    if (![self.session canAddOutput:output]) {
        *outResult = qr_json(NO, nil, @"无法初始化二维码扫描");
        return;
    }
    [self.session addOutput:output];

    self.window = [[EasyNetQRWindow alloc] initWithContentRect:NSMakeRect(0, 0, 520, 560)
                                                       styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
                                                         backing:NSBackingStoreBuffered
                                                           defer:NO];
    self.window.title = @"扫描订阅二维码";
    self.window.releasedWhenClosed = NO;
    self.window.delegate = self;
    __weak EasyNetQRController *weakSelf = self;
    self.window.onCancel = ^{
        [weakSelf cancel];
    };

    NSView *content = [[NSView alloc] initWithFrame:self.window.contentView.bounds];
    content.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    self.window.contentView = content;

    EasyNetQRPreviewView *preview = [[EasyNetQRPreviewView alloc] initWithFrame:NSMakeRect(0, 64, 520, 496)];
    preview.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    preview.wantsLayer = YES;
    [content addSubview:preview];

    NSTextField *hint = [NSTextField labelWithString:@"将订阅二维码放入取景框内 · Esc 取消"];
    hint.alignment = NSTextAlignmentCenter;
    hint.textColor = [NSColor secondaryLabelColor];
    hint.frame = NSMakeRect(12, 22, 360, 20);
    hint.autoresizingMask = NSViewWidthSizable;
    [content addSubview:hint];

    NSButton *cancelButton = [NSButton buttonWithTitle:@"取消" target:self action:@selector(cancelButton)];
    cancelButton.bezelStyle = NSBezelStyleRounded;
    cancelButton.frame = NSMakeRect(404, 14, 104, 32);
    cancelButton.autoresizingMask = NSViewMinXMargin;
    [content addSubview:cancelButton];

    self.previewLayer = [AVCaptureVideoPreviewLayer layerWithSession:self.session];
    self.previewLayer.videoGravity = AVLayerVideoGravityResizeAspectFill;
    self.previewLayer.frame = preview.bounds;
    [preview.layer addSublayer:self.previewLayer];

    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        [self.session startRunning];
    });
    [self.window center];
    [self.window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    [NSApp runModalForWindow:self.window];

    if (self.finished && self.success && self.resultText.length) {
        *outResult = qr_json(YES, self.resultText, nil);
    } else {
        *outResult = qr_json(NO, nil, self.errorMessage);
    }
}

- (void)captureOutput:(AVCaptureOutput *)output
    didOutputSampleBuffer:(CMSampleBufferRef)sampleBuffer
           fromConnection:(AVCaptureConnection *)connection {
    (void)output; (void)connection;
    if (self.finished) return;
    CVPixelBufferRef buffer = CMSampleBufferGetImageBuffer(sampleBuffer);
    if (!buffer) return;
    CIImage *image = [CIImage imageWithCVPixelBuffer:buffer];
    NSArray<CIFeature *> *features = [self.detector featuresInImage:image] ?: @[];
    for (CIFeature *feature in features) {
        if (![feature isKindOfClass:[CIQRCodeFeature class]]) continue;
        CIQRCodeFeature *qr = (CIQRCodeFeature *)feature;
        NSString *message = [qr.messageString stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
        if (message.length == 0) continue;
        dispatch_async(dispatch_get_main_queue(), ^{
            [self succeedWithText:message];
        });
        return;
    }
}

@end

char *easynet_qr_scan(void) {
    AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeVideo];
    if (status == AVAuthorizationStatusNotDetermined) {
        dispatch_semaphore_t semaphore = dispatch_semaphore_create(0);
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeVideo completionHandler:^(__unused BOOL granted) {
            dispatch_semaphore_signal(semaphore);
        }];
        dispatch_semaphore_wait(semaphore, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(60 * NSEC_PER_SEC)));
        status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeVideo];
    }
    if (status != AVAuthorizationStatusAuthorized) {
        return qr_json(NO, nil, @"需要相机权限才能扫描二维码，请在系统设置中允许 EasyNet 使用相机");
    }
    __block char *result = NULL;
    void (^run)(void) = ^{
        @autoreleasepool {
            EasyNetQRController *controller = [[EasyNetQRController alloc] init];
            [controller runAndReturnJSON:&result];
        }
    };
    if ([NSThread isMainThread]) {
        run();
    } else {
        dispatch_sync(dispatch_get_main_queue(), run);
    }
    return result ? result : qr_json(NO, nil, @"无法扫描二维码");
}
