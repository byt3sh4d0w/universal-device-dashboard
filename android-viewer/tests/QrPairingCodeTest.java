package io.universaldevicedashboard.viewer;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.RGBLuminanceSource;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.ImageIO;

public final class QrPairingCodeTest {
    public static void main(String[] args) throws Exception {
        BufferedImage image = ImageIO.read(new File(args[0]));
        int width = image.getWidth();
        int height = image.getHeight();
        int[] pixels = image.getRGB(0, 0, width, height, null, 0, width);
        BinaryBitmap qr = new BinaryBitmap(new HybridBinarizer(new RGBLuminanceSource(width, height, pixels)));
        String code = new QRCodeReader().decode(qr).getText();
        PairingCode parsed = PairingCode.parse(code);
        if (parsed.legacy || parsed.port != 7443 || !"192.168.1.20".equals(parsed.address.getHostAddress())) {
            throw new AssertionError("Invalid desktop QR pairing payload");
        }
        System.out.println("Desktop QR decoded and parsed successfully.");
    }
}
