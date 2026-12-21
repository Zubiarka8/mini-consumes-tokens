package example.storefront.service;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Component;
import org.springframework.transaction.event.TransactionPhase;
import org.springframework.transaction.event.TransactionalEventListener;

/** Local mail backend: each confirmation is a text file, written only after the order transaction commits. */
@Component
public class OrderMailer {
    private final Path directory;

    public OrderMailer(@Value("${store.mail.dir}") String directory) {
        this.directory = Path.of(directory);
    }

    @TransactionalEventListener(phase = TransactionPhase.AFTER_COMMIT)
    public void send(CheckoutService.OrderPlaced message) {
        try {
            Files.createDirectories(directory);
            Files.writeString(directory.resolve("mail-" + Instant.now().toEpochMilli() + "-" + message.to() + ".txt"),
                    "To: " + message.to() + "\nSubject: " + message.subject() + "\n\n" + message.body() + "\n");
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
