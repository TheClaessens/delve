// encode <width> <height> <fps> <output.mp4|output.gif>  (raw RGBA8 frames on stdin)
import AVFoundation
import ImageIO
import UniformTypeIdentifiers

// Output is built in a private directory and moved into place at the end, so a failure leaves nothing
// behind. A directory, because AVAssetWriter can leave side files next to the file it writes.
var workDirectory: String?

func removeWorkDirectory() {
    if let path = workDirectory { try? FileManager.default.removeItem(atPath: path) }
}

func fail(_ message: String) -> Never {
    removeWorkDirectory()
    FileHandle.standardError.write(Data("encode: \(message)\n".utf8))
    exit(1)
}

/// Fills `frame` from stdin. Returns false at a clean end of input.
func readFrame(into frame: inout [UInt8]) -> Bool {
    var filled = 0
    frame.withUnsafeMutableBytes { buffer in
        while filled < buffer.count {
            let n = read(STDIN_FILENO, buffer.baseAddress! + filled, buffer.count - filled)
            if n == 0 { break }
            if n < 0 {
                if errno == EINTR { continue }
                fail("cannot read stdin: \(String(cString: strerror(errno)))")
            }
            filled += n
        }
    }
    if filled != 0 && filled != frame.count { fail("partial final frame (\(filled) of \(frame.count) bytes)") }
    return filled != 0
}

func writeMP4(to url: URL, width: Int, height: Int, fps: Int32) async throws {
    let evenWidth = width & ~1, evenHeight = height & ~1
    if evenWidth == 0 || evenHeight == 0 { fail("mp4 needs at least 2x2 pixels") }

    let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
    writer.shouldOptimizeForNetworkUse = true
    let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264,
        AVVideoWidthKey: evenWidth,
        AVVideoHeightKey: evenHeight,
        AVVideoColorPropertiesKey: [
            AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
            AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
            AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
        ],
        AVVideoCompressionPropertiesKey: [
            AVVideoQualityKey: 0.85,
            AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
        ],
    ])
    let receiver = writer.inputPixelBufferReceiver(for: input, pixelBufferAttributes: CVPixelBufferCreationAttributes(
        pixelFormatType: CVPixelFormatType(rawValue: kCVPixelFormatType_32BGRA),
        size: CVImageSize(width: evenWidth, height: evenHeight)))
    try writer.start()
    writer.startSession(atSourceTime: .zero)
    guard let pool = receiver.pixelBufferPool else { fail("cannot create pixel buffer pool") }

    var frame = [UInt8](repeating: 0, count: width * height * 4)
    var count: Int64 = 0
    while readFrame(into: &frame) {
        let buffer = try autoreleasepool {
            let mutable = try pool.makeMutablePixelBuffer()
            mutable.withUnsafeBuffer { pixels in
                CVPixelBufferLockBaseAddress(pixels, [])
                let base = CVPixelBufferGetBaseAddress(pixels)!.assumingMemoryBound(to: UInt8.self)
                let stride = CVPixelBufferGetBytesPerRow(pixels)
                for y in 0..<evenHeight {
                    var source = y * width * 4, target = y * stride
                    for _ in 0..<evenWidth {
                        base[target] = frame[source + 2]
                        base[target + 1] = frame[source + 1]
                        base[target + 2] = frame[source]
                        base[target + 3] = 255
                        source += 4
                        target += 4
                    }
                }
                CVPixelBufferUnlockBaseAddress(pixels, [])

                // The same transfer function on both sides keeps the pixel values unchanged, as browsers expect.
                CVBufferSetAttachment(pixels, kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_709_2, .shouldPropagate)
                CVBufferSetAttachment(pixels, kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_ITU_R_709_2, .shouldPropagate)
            }
            return CVReadOnlyPixelBuffer(mutable)
        }
        // Waits until the encoder is ready for more.
        try await receiver.append(buffer, with: CMTime(value: count, timescale: fps))
        count += 1
    }
    if count == 0 { fail("no frames on stdin") }

    receiver.finish()
    // Makes the last frame last as long as the others.
    writer.endSession(atSourceTime: CMTime(value: count, timescale: fps))
    await writer.finishWriting()
    if writer.status != .completed { fail("cannot finish mp4: \(writer.error?.localizedDescription ?? "unknown error")") }
}

func writeGIF(to url: URL, width: Int, height: Int, fps: Int32) {
    // ImageIO needs the frame count up front, so all frames are held in memory.
    var images: [CGImage] = []
    var frame = [UInt8](repeating: 0, count: width * height * 4)
    let colorSpace = CGColorSpace(name: CGColorSpace.sRGB)!
    let bitmapInfo = CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue)
    while readFrame(into: &frame) {
        guard let provider = CGDataProvider(data: Data(frame) as CFData),
              let image = CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                                  bytesPerRow: width * 4, space: colorSpace, bitmapInfo: bitmapInfo,
                                  provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
        else { fail("cannot create image") }
        images.append(image)
    }
    if images.isEmpty { fail("no frames on stdin") }

    guard let gif = CGImageDestinationCreateWithURL(url as CFURL, UTType.gif.identifier as CFString, images.count, nil)
    else { fail("cannot create gif") }
    let looping = [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]]
    CGImageDestinationSetProperties(gif, looping as CFDictionary)
    // Rounding the running total, not each delay, keeps the whole duration right.
    func centiseconds(_ frames: Int) -> Int { Int((Double(frames) * 100 / Double(fps)).rounded()) }
    for (index, image) in images.enumerated() {
        autoreleasepool {
            let delay = Double(centiseconds(index + 1) - centiseconds(index)) / 100
            let properties = [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFDelayTime: delay]]
            CGImageDestinationAddImage(gif, image, properties as CFDictionary)
        }
    }
    if !CGImageDestinationFinalize(gif) { fail("cannot write gif") }
}

let arguments = Array(CommandLine.arguments.dropFirst())
// 65535 is the GIF limit and also keeps width * height * 4 from overflowing.
guard arguments.count == 4,
      let width = Int(arguments[0]), (1...65535).contains(width),
      let height = Int(arguments[1]), (1...65535).contains(height),
      let fps = Int32(arguments[2]), fps > 0
else { fail("usage: encode <width> <height> <fps> <output.mp4|output.gif>") }

let output = arguments[3]
let kind = (output as NSString).pathExtension.lowercased()
if kind != "mp4" && kind != "gif" { fail("output must end in .mp4 or .gif") }

var template = Array("\(output).XXXXXX".utf8CString)
guard let directory = template.withUnsafeMutableBufferPointer({ mkdtemp($0.baseAddress!) })
else { fail("cannot write \(output): \(String(cString: strerror(errno)))") }
workDirectory = String(cString: directory)
let temporary = "\(String(cString: directory))/output.\(kind)"
let temporaryURL = URL(fileURLWithPath: temporary)
if kind == "mp4" {
    do { try await writeMP4(to: temporaryURL, width: width, height: height, fps: fps) } catch { fail(error.localizedDescription) }
} else {
    writeGIF(to: temporaryURL, width: width, height: height, fps: fps)
}
if rename(temporary, output) != 0 { fail("cannot write \(output): \(String(cString: strerror(errno)))") }
removeWorkDirectory()
