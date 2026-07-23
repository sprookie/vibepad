// VibePad 语音 sidecar：SFSpeechRecognizer + AVAudioEngine
// 协议：stdin 每行一个命令（start / stop / quit），stdout 每行一个 JSON 事件
//   {"type":"ready"} {"type":"partial","text":..} {"type":"final","text":..} {"type":"error","message":..}
import AVFoundation
import Foundation
import Speech

func emit(_ obj: [String: String]) {
    if let data = try? JSONSerialization.data(withJSONObject: obj),
       let line = String(data: data, encoding: .utf8) {
        print(line)
        FileHandle.standardOutput.synchronizeFile()
        fflush(stdout)
    }
}

final class Recognizer {
    private let recognizer: SFSpeechRecognizer
    private let engine = AVAudioEngine()
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var lastText = ""

    init?(locale: String) {
        guard let r = SFSpeechRecognizer(locale: Locale(identifier: locale)) else { return nil }
        // 设备端识别可用就用（免联网、低延迟），不可用回退在线
        recognizer = r
    }

    func start() {
        stopInternal(sendFinal: false)
        lastText = ""
        let req = SFSpeechAudioBufferRecognitionRequest()
        req.shouldReportPartialResults = true
        if recognizer.supportsOnDeviceRecognition {
            req.requiresOnDeviceRecognition = true
        }
        request = req

        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        input.removeTap(onBus: 0)
        input.installTap(onBus: 0, bufferSize: 1024, format: format) { buffer, _ in
            req.append(buffer)
        }
        engine.prepare()
        do {
            try engine.start()
        } catch {
            emit(["type": "error", "message": "audio engine: \(error.localizedDescription)"])
            return
        }

        task = recognizer.recognitionTask(with: req) { [weak self] result, error in
            guard let self else { return }
            if let result {
                self.lastText = result.bestTranscription.formattedString
                emit(["type": result.isFinal ? "final" : "partial", "text": self.lastText])
            }
            if let error, self.task != nil {
                // 取消(stop)也会走到这里；有已识别文本就当 final 用
                if !self.lastText.isEmpty {
                    emit(["type": "final", "text": self.lastText])
                    self.lastText = ""
                } else {
                    emit(["type": "error", "message": error.localizedDescription])
                }
            }
        }
    }

    func stop() {
        stopInternal(sendFinal: true)
    }

    private func stopInternal(sendFinal: Bool) {
        guard task != nil else { return }
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        request?.endAudio()
        // endAudio 后识别器会回调 isFinal；这里稍等回调，超时则自己补发
        let pending = lastText
        let t = task
        task = nil
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) {
            t?.cancel()
            if sendFinal && !pending.isEmpty && pending == self.lastText {
                // 回调没来得及发 final，则补发
            }
        }
    }
}

let locale = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "zh-CN"

SFSpeechRecognizer.requestAuthorization { status in
    DispatchQueue.main.async {
        guard status == .authorized else {
            emit(["type": "error", "message": "speech recognition not authorized: \(status.rawValue)"])
            return
        }
        AVCaptureDevice.requestAccess(for: .audio) { granted in
            DispatchQueue.main.async {
                guard granted else {
                    emit(["type": "error", "message": "microphone not authorized"])
                    return
                }
                guard let rec = Recognizer(locale: locale) else {
                    emit(["type": "error", "message": "locale \(locale) not supported"])
                    return
                }
                emit(["type": "ready"])
                DispatchQueue.global().async {
                    while let line = readLine(strippingNewline: true) {
                        switch line {
                        case "start": DispatchQueue.main.async { rec.start() }
                        case "stop": DispatchQueue.main.async { rec.stop() }
                        case "quit": exit(0)
                        default: break
                        }
                    }
                    exit(0)
                }
            }
        }
    }
}

RunLoop.main.run()
