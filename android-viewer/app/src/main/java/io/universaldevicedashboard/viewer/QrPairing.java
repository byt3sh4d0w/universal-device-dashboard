package io.universaldevicedashboard.viewer;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.RGBLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

import java.io.IOException;
import java.io.InputStream;
import java.util.Collections;

final class QrPairing {
    private static final int MAX_EDGE = 1600;

    private QrPairing() {}

    static String decode(InputStream boundsInput, InputStream imageInput) throws IOException, ReaderException {
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeStream(boundsInput, null, options);
        if (options.outWidth <= 0 || options.outHeight <= 0) throw new IOException("Image unavailable");
        options.inSampleSize = 1;
        while (Math.max(options.outWidth, options.outHeight) / options.inSampleSize > MAX_EDGE) {
            options.inSampleSize *= 2;
        }
        options.inJustDecodeBounds = false;
        Bitmap image = BitmapFactory.decodeStream(imageInput, null, options);
        try {
            return decode(image);
        } finally {
            if (image != null) image.recycle();
        }
    }

    static String decode(Bitmap image) throws IOException, ReaderException {
        if (image == null || image.getWidth() > MAX_EDGE || image.getHeight() > MAX_EDGE) {
            throw new IOException("QR image unavailable or too large");
        }
        int width = image.getWidth();
        int height = image.getHeight();
        int[] pixels = new int[width * height];
        image.getPixels(pixels, 0, width, 0, 0, width, height);
        BinaryBitmap qr = new BinaryBitmap(new HybridBinarizer(new RGBLuminanceSource(width, height, pixels)));
        String text = new QRCodeReader().decode(qr, Collections.singletonMap(DecodeHintType.TRY_HARDER, true)).getText();
        PairingCode.parse(text);
        return text;
    }
}
