import AVFoundation
import AppKit
import CoreImage
import CoreMedia
import Foundation

private func writeStderr(_ message: String) {
    FileHandle.standardError.write(Data((message + "\n").utf8))
}

private func emitAndExit(_ text: String) {
    FileHandle.standardOutput.write(Data((text + "\n").utf8))
    exit(0)
}

final class ScannerWindow: NSWindow {
    var onCancel: (() -> Void)?

    override func cancelOperation(_ sender: Any?) {
        onCancel?()
    }
}

final class PreviewView: NSView {
    override func layout() {
        super.layout()
        layer?.sublayers?.forEach { $0.frame = bounds }
    }
}

final class ScannerDelegate: NSObject, NSApplicationDelegate, AVCaptureVideoDataOutputSampleBufferDelegate, NSWindowDelegate {
    private let session = AVCaptureSession()
    private var previewLayer: AVCaptureVideoPreviewLayer?
    private var window: ScannerWindow?
    private var finished = false
    private let imagePath: String?
    private let frameQueue = DispatchQueue(label: "com.easynet.macos.qrscan.frames", qos: .userInitiated)
    private let detector = CIDetector(
        ofType: CIDetectorTypeQRCode,
        context: nil,
        options: [CIDetectorAccuracy: CIDetectorAccuracyHigh]
    )

    init(imagePath: String?) {
        self.imagePath = imagePath
        super.init()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let imagePath {
            decodeImage(path: imagePath)
            return
        }
        NSApp.setActivationPolicy(.accessory)
        setupWindow()
        startCamera()
    }

    private func decodeImage(path: String) {
        guard let image = NSImage(contentsOfFile: path),
              let cgImage = image.cgImage(forProposedRect: nil, context: nil, hints: nil)
        else {
            writeStderr("无法读取二维码图片：\(path)")
            exit(1)
        }
        let detector = CIDetector(
            ofType: CIDetectorTypeQRCode,
            context: nil,
            options: [CIDetectorAccuracy: CIDetectorAccuracyHigh]
        )
        let features = detector?.features(in: CIImage(cgImage: cgImage)) ?? []
        for feature in features {
            if let code = feature as? CIQRCodeFeature,
               let message = code.messageString?.trimmingCharacters(in: .whitespacesAndNewlines),
               !message.isEmpty
            {
                emitAndExit(message)
            }
        }
        writeStderr("图片中未找到二维码")
        exit(1)
    }

    private func setupWindow() {
        let window = ScannerWindow(
            contentRect: NSRect(x: 0, y: 0, width: 520, height: 560),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        window.title = "扫描订阅二维码"
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.onCancel = { [weak self] in self?.cancel() }

        let content = NSView(frame: window.contentView?.bounds ?? .zero)
        content.autoresizingMask = [.width, .height]
        window.contentView = content

        let preview = PreviewView(frame: NSRect(x: 0, y: 64, width: 520, height: 496))
        preview.autoresizingMask = [.width, .height]
        preview.wantsLayer = true
        content.addSubview(preview)

        let hint = NSTextField(labelWithString: "将订阅二维码放入取景框内 · Esc 取消")
        hint.alignment = .center
        hint.textColor = .secondaryLabelColor
        hint.frame = NSRect(x: 12, y: 22, width: 360, height: 20)
        hint.autoresizingMask = [.width]
        content.addSubview(hint)

        let cancel = NSButton(title: "取消", target: self, action: #selector(cancelButton))
        cancel.bezelStyle = .rounded
        cancel.frame = NSRect(x: 404, y: 14, width: 104, height: 32)
        cancel.autoresizingMask = [.minXMargin]
        content.addSubview(cancel)

        let layer = AVCaptureVideoPreviewLayer(session: session)
        layer.videoGravity = .resizeAspectFill
        layer.frame = preview.bounds
        preview.layer?.addSublayer(layer)
        previewLayer = layer

        self.window = window
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    @objc private func cancelButton() {
        cancel()
    }

    func windowWillClose(_ notification: Notification) {
        cancel()
    }

    private func startCamera() {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            configureSession()
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .video) { [weak self] granted in
                DispatchQueue.main.async {
                    if granted {
                        self?.configureSession()
                    } else {
                        self?.fail("需要相机权限才能扫描二维码，请在系统设置中允许 EasyNet 使用相机")
                    }
                }
            }
        default:
            fail("需要相机权限才能扫描二维码，请在系统设置中允许 EasyNet 使用相机")
        }
    }

    private func configureSession() {
        guard let device = AVCaptureDevice.default(for: .video) else {
            fail("当前设备没有可用的摄像头")
            return
        }
        guard let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input) else {
            fail("无法访问摄像头")
            return
        }
        session.addInput(input)
        if session.canSetSessionPreset(.high) {
            session.sessionPreset = .high
        }
        let output = AVCaptureVideoDataOutput()
        output.alwaysDiscardsLateVideoFrames = true
        output.setSampleBufferDelegate(self, queue: frameQueue)
        guard session.canAddOutput(output) else {
            fail("无法初始化二维码扫描")
            return
        }
        session.addOutput(output)
        previewLayer?.session = session
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            self?.session.startRunning()
        }
    }

    func captureOutput(
        _ output: AVCaptureOutput,
        didOutput sampleBuffer: CMSampleBuffer,
        from connection: AVCaptureConnection
    ) {
        if finished {
            return
        }
        guard let imageBuffer = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }
        let image = CIImage(cvPixelBuffer: imageBuffer)
        let features = detector?.features(in: image) ?? []
        for feature in features {
            if let code = feature as? CIQRCodeFeature,
               let message = code.messageString?.trimmingCharacters(in: .whitespacesAndNewlines),
               !message.isEmpty
            {
                DispatchQueue.main.async { [weak self] in
                    self?.succeed(message)
                }
                return
            }
        }
    }

    private func succeed(_ text: String) {
        guard !finished else { return }
        finished = true
        if session.isRunning {
            DispatchQueue.global(qos: .userInitiated).async { [session] in
                session.stopRunning()
                DispatchQueue.main.async { emitAndExit(text) }
            }
        } else {
            emitAndExit(text)
        }
    }

    private func cancel() {
        guard !finished else { return }
        finished = true
        if session.isRunning {
            session.stopRunning()
        }
        writeStderr("已取消扫描二维码")
        exit(1)
    }

    private func fail(_ message: String) {
        guard !finished else { return }
        finished = true
        if session.isRunning {
            session.stopRunning()
        }
        writeStderr(message)
        exit(1)
    }
}

var imagePath: String?
var args = Array(CommandLine.arguments.dropFirst())
var index = 0
while index < args.count {
    if args[index] == "--image", index + 1 < args.count {
        imagePath = args[index + 1]
        index += 2
    } else {
        index += 1
    }
}

let app = NSApplication.shared
let delegate = ScannerDelegate(imagePath: imagePath)
app.delegate = delegate
app.run()
