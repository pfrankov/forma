import AppKit

// The three intersecting tilted loops of the web wordmark.
let directory = URL(fileURLWithPath:CommandLine.arguments[1])
for n in [16,32,128,256,512] {
    for scale in [1,2] {
        let side = n * scale
        let bitmap = NSBitmapImageRep(bitmapDataPlanes:nil, pixelsWide:side, pixelsHigh:side,
            bitsPerSample:8, samplesPerPixel:4, hasAlpha:true,isPlanar:false,
            colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep:bitmap)
        let transform = NSAffineTransform()
        transform.scale(by:CGFloat(side)/1024)
        transform.concat()
        let tile = NSBezierPath(roundedRect:NSRect(x:100,y:100,width:824,height:824),xRadius:183,yRadius:183)
        let ink = NSColor(srgbRed:0.085,green:0.066,blue:0.078,alpha:1)
        let ember = NSColor(srgbRed:0.32,green:0.12,blue:0.092,alpha:1)
        NSGradient(colors:[ember,ink,ink])!.draw(in:tile,angle:45)
        let rotate = NSAffineTransform()
        rotate.translateX(by:512,yBy:512)
        rotate.rotate(byDegrees:-25)
        rotate.concat()
        for j in -1...1 {
            let h: CGFloat = j==0 ? 292:237
            let ring=NSBezierPath(ovalIn:NSRect(x:CGFloat(j)*127-133,y:-h,width:266,height:2*h))
            ring.lineWidth=n<=32 ? 52:38
            NSColor(srgbRed:1,green:CGFloat(0.69+Double(j)*0.18),blue:CGFloat(0.48+Double(j)*0.23),alpha:1).setStroke()
            ring.stroke()
        }
        let url=directory.appendingPathComponent("icon_\(n)x\(n)"+(scale==1 ? "":"@2x")+".png")
        try bitmap.representation(using:.png,properties:[:])!.write(to:url)
        NSGraphicsContext.current = nil
    }
}
