// Makes the icon iOS wants from Blitfin's drawing (docs/decisions/0059, 0083): the blocks
// on the tile's colour from edge to edge, with nothing see-through. iOS cuts an icon's
// corners itself and fills what is see-through: the tile in its margin, as macOS wants
// it, stands in a white frame there.
// usage: swift icon.swift <drawing.svg> <picture.png>
import CoreGraphics
import Foundation
import ImageIO

func stop(_ why: String) -> Never {
    FileHandle.standardError.write(Data((why + "\n").utf8))
    exit(1)
}

let arguments = CommandLine.arguments
guard arguments.count == 3 else { stop("usage: swift icon.swift <drawing.svg> <picture.png>") }
guard let drawing = try? String(contentsOfFile: arguments[1], encoding: .utf8) else {
    stop("\(arguments[1]): not to be read")
}

func colour(_ hex: Substring) -> CGColor {
    let value = UInt32(hex.dropFirst(), radix: 16) ?? 0
    let part = { (shift: UInt32) in CGFloat(value >> shift & 0xff) / 255 }
    return CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
}

// Every rect of the drawing: where it is, how round, and its colour. The tile is first.
let rect = try NSRegularExpression(
    pattern: ##"<rect x="([\d.]+)" y="([\d.]+)" width="([\d.]+)" height="([\d.]+)" rx="([\d.]+)" fill="(#[0-9a-fA-F]{6})""##)
let rects = rect.matches(in: drawing, range: NSRange(drawing.startIndex..., in: drawing)).map { found in
    let part = { (at: Int) in Range(found.range(at: at), in: drawing).map { drawing[$0] } ?? "" }
    let number = { (at: Int) in CGFloat(Double(part(at)) ?? 0) }
    return (
        place: CGRect(x: number(1), y: number(2), width: number(3), height: number(4)),
        round: number(5), fill: colour(part(6))
    )
}
guard let tile = rects.first, rects.count > 1 else { stop("\(arguments[1]): no tile and blocks found in it") }

let side: CGFloat = 1024
guard let srgb = CGColorSpace(name: CGColorSpace.sRGB),
    let picture = CGContext(
        data: nil, width: Int(side), height: Int(side), bitsPerComponent: 8, bytesPerRow: 0,
        space: srgb, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
else { stop("no picture to draw into") }
picture.setFillColor(tile.fill)
picture.fill(CGRect(x: 0, y: 0, width: side, height: side))
// A drawing counts down from its top. The tile, grown to the whole square, takes the
// blocks with it.
let grown = side / tile.place.width
picture.translateBy(x: side / 2, y: side / 2)
picture.scaleBy(x: grown, y: -grown)
picture.translateBy(x: -tile.place.midX, y: -tile.place.midY)
for block in rects.dropFirst() {
    picture.setFillColor(block.fill)
    picture.addPath(
        CGPath(roundedRect: block.place, cornerWidth: block.round, cornerHeight: block.round, transform: nil))
    picture.fillPath()
}
guard let image = picture.makeImage(),
    let file = CGImageDestinationCreateWithURL(
        URL(fileURLWithPath: arguments[2]) as CFURL, "public.png" as CFString, 1, nil)
else { stop("\(arguments[2]): not to be written") }
CGImageDestinationAddImage(file, image, nil)
guard CGImageDestinationFinalize(file) else { stop("\(arguments[2]): not written") }
