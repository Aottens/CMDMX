import Foundation
import Vision
import AppKit
// Frames are zoom crops of screen region x 555..920, y 215..480. Prints: file, clock, F1..F4 dimmer cell text.
func recognise(_ cg: CGImage) -> [String] {
  let r = VNRecognizeTextRequest(); r.recognitionLevel = .accurate; r.usesLanguageCorrection = false
  try? VNImageRequestHandler(cgImage: cg, options: [:]).perform([r])
  return (r.results ?? []).compactMap { $0.topCandidates(1).first?.string }
}
func mono(_ cg: CGImage) -> CGImage {
  let w = cg.width, h = cg.height
  var px = [UInt8](repeating: 0, count: w * h * 4)
  let c = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  c.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
  for i in 0..<(w * h) {
    let m = Int(max(px[4*i], px[4*i+1], px[4*i+2]))
    let v = UInt8(max(0, min(255, 255 - (m - 45) * 2)))
    px[4*i] = v; px[4*i+1] = v; px[4*i+2] = v; px[4*i+3] = 255
  }
  return c.makeImage()!
}
func enlarge(_ cg: CGImage, _ k: Int, _ copies: Int, _ bg: Double = 0.13) -> CGImage {
  let w = cg.width * k, h = cg.height * k, pad = 30
  let c = CGContext(data: nil, width: (w + pad) * copies + pad, height: h + 2 * pad, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  c.setFillColor(CGColor(red: bg, green: bg, blue: bg, alpha: 1)); c.fill(CGRect(x: 0, y: 0, width: c.width, height: c.height))
  c.interpolationQuality = .high
  for i in 0..<copies { c.draw(cg, in: CGRect(x: pad + (w + pad) * i, y: pad, width: w, height: h)) }
  return c.makeImage()!
}
for path in CommandLine.arguments.dropFirst() {
  guard let img = NSImage(contentsOfFile: path), let cg = img.cgImage(forProposedRect: nil, context: nil, hints: nil) else { continue }
  let W = Double(cg.width), H = Double(cg.height)
  if cg.width > 600 || cg.width < 250 { continue }
  var clock = "?"
  let top = cg.cropping(to: CGRect(x: 0, y: 0, width: W, height: H * 0.11))!
  for (k, src, bg) in [(4, top, 0.13), (4, mono(top), 1.0), (3, top, 0.13), (6, mono(top), 1.0)] {
    for s in recognise(enlarge(src, k, 1, bg)) { if let m = s.range(of: #"\d{3}[.,]\d{2}"#, options: .regularExpression) { clock = String(s[m]).replacingOccurrences(of: ",", with: "."); break } }
    if clock != "?" { break }
  }
  var vals: [String] = []
  for row in [0.675, 0.768, 0.864, 0.957] {
    let y = (row - 0.042) * H
    let cell = cg.cropping(to: CGRect(x: W * 0.905, y: y, width: W * 0.09, height: min(H * 0.084, H - y)))!
    var t = "?"
    // the same cell repeated: Vision finds short numbers more reliably, and the copies must agree
    for (k, src, bg) in [(6, cell, 0.13), (6, mono(cell), 1.0), (4, mono(cell), 1.0), (5, cell, 0.13), (8, mono(cell), 1.0), (8, cell, 0.13), (3, mono(cell), 1.0)] {
      let parts = recognise(enlarge(src, k, 3, bg)).joined(separator: " ").split(separator: " ").map(String.init)
      if parts.count == 3 && parts[0] == parts[1] && parts[1] == parts[2] { t = parts[0]; break }
      if parts.count == 1 && parts[0].count % 3 == 0 { let n = parts[0].count / 3; let a = String(parts[0].prefix(n)); if a + a + a == parts[0] { t = a; break } }
    }
    vals.append(t)
  }
  print("\(path)\t\(clock)\t\(vals.joined(separator: "\t"))")
}
