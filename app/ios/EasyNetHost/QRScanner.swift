import AVFoundation
import UIKit

/// Minimal camera QR scanner presented modally for subscription URL import.
final class QRScannerViewController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    private let session = AVCaptureSession()
    private let onResult: (Result<String, Error>) -> Void
    private var finished = false
    private var previewLayer: AVCaptureVideoPreviewLayer?

    init(onResult: @escaping (Result<String, Error>) -> Void) {
        self.onResult = onResult
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not supported")
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        title = "扫描二维码"
        navigationItem.leftBarButtonItem = UIBarButtonItem(
            barButtonSystemItem: .cancel,
            target: self,
            action: #selector(cancelTapped)
        )

        guard let device = AVCaptureDevice.default(for: .video) else {
            complete(.failure(NSError(domain: "EasyNetQR", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "当前设备没有可用的摄像头",
            ])))
            return
        }
        guard let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input) else {
            complete(.failure(NSError(domain: "EasyNetQR", code: 2, userInfo: [
                NSLocalizedDescriptionKey: "无法访问摄像头，请在系统设置中允许相机权限",
            ])))
            return
        }
        session.addInput(input)
        let output = AVCaptureMetadataOutput()
        guard session.canAddOutput(output) else {
            complete(.failure(NSError(domain: "EasyNetQR", code: 3, userInfo: [
                NSLocalizedDescriptionKey: "无法初始化二维码扫描",
            ])))
            return
        }
        session.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        output.metadataObjectTypes = [.qr]

        let preview = AVCaptureVideoPreviewLayer(session: session)
        preview.videoGravity = .resizeAspectFill
        preview.frame = view.bounds
        view.layer.addSublayer(preview)
        previewLayer = preview
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        previewLayer?.frame = view.bounds
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard !finished else { return }
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            self?.session.startRunning()
        }
    }

    @objc private func cancelTapped() {
        complete(.failure(NSError(domain: "EasyNetQR", code: 4, userInfo: [
            NSLocalizedDescriptionKey: "已取消扫描二维码",
        ])))
    }

    func metadataOutput(
        _ output: AVCaptureMetadataOutput,
        didOutput metadataObjects: [AVMetadataObject],
        from connection: AVCaptureConnection
    ) {
        guard let code = (metadataObjects.first as? AVMetadataMachineReadableCodeObject)?.stringValue,
              !code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        else { return }
        complete(.success(code.trimmingCharacters(in: .whitespacesAndNewlines)))
    }

    private func complete(_ result: Result<String, Error>) {
        guard !finished else { return }
        finished = true
        if session.isRunning {
            DispatchQueue.global(qos: .userInitiated).async { [weak self] in
                self?.session.stopRunning()
            }
        }
        let deliver = { [onResult] in onResult(result) }
        if presentingViewController != nil {
            dismiss(animated: true, completion: deliver)
        } else {
            deliver()
        }
    }
}
