// The app icon at <size> (default 1024x1024) from ios/assets/app-icon-source.png (ic, 16 Nov 2026: the painted
// Poring-in-Prontera-field icon, 1024x1024; design/icon/): high-quality resampling, opaque (no alpha).
// The Android adaptive icon's layers are ios/assets/app-icon-android-{foreground,background}.png (android/build.sh).
// Usage: xcrun swift ios/scripts/upscale-icon.swift <source.png> <out.png> [size]
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let args = CommandLine.arguments
let size = args.count > 3 ? Int(args[3])! : 1024
guard let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: args[1]) as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(src, 0, nil) else { fatalError("cannot read \(args[1])") }
let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                    space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
ctx.interpolationQuality = .high
ctx.draw(image, in: CGRect(x: 0, y: 0, width: size, height: size))
let out = ctx.makeImage()!
let dest = CGImageDestinationCreateWithURL(URL(fileURLWithPath: args[2]) as CFURL, UTType.png.identifier as CFString, 1, nil)!
CGImageDestinationAddImage(dest, out, nil)
guard CGImageDestinationFinalize(dest) else { fatalError("cannot write \(args[2])") }
print("\(args[2]): \(size)x\(size), resampled from \(image.width)x\(image.height)")
