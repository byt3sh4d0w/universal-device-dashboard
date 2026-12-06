import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.MethodTransform;
import java.lang.classfile.attribute.MethodParametersAttribute;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

final class PrepareDexInput {
    public static void main(String[] args) throws Exception {
        // D8 in SDK Build Tools 34 crashes on valid unnamed synthetic Java parameters.
        // Remove only the optional reflection metadata for affected methods in staging.
        var transform = ClassTransform.transformingMethods(MethodTransform.dropping(element ->
                element instanceof MethodParametersAttribute parameters
                        && parameters.parameters().stream().anyMatch(parameter -> parameter.name().isEmpty())));
        var classFile = ClassFile.of();
        try (var jar = new ZipInputStream(Files.newInputStream(Path.of(args[0])));
             var output = new ZipOutputStream(Files.newOutputStream(Path.of(args[1])))) {
            for (ZipEntry entry; (entry = jar.getNextEntry()) != null;) {
                output.putNextEntry(new ZipEntry(entry.getName()));
                if (entry.getName().endsWith(".class") && !entry.getName().equals("module-info.class")) {
                    output.write(classFile.transformClass(classFile.parse(jar.readAllBytes()), transform));
                } else {
                    jar.transferTo(output);
                }
                output.closeEntry();
            }
        }
    }
}
