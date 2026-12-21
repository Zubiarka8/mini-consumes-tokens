package example.storefront.config;

import example.storefront.service.SeedService;
import lombok.RequiredArgsConstructor;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import org.springframework.boot.autoconfigure.condition.ConditionalOnProperty;
import org.springframework.stereotype.Component;

/** Runs the seed at startup when {@code store.seed=true}; the password comes from {@code STORE_SEED_PASSWORD}. */
@Component
@ConditionalOnProperty(name = "store.seed", havingValue = "true")
@RequiredArgsConstructor
public class SeedRunner implements ApplicationRunner {
    private final SeedService seeds;

    @Value("${store.seed.password:}")
    private String password;

    @Override
    public void run(ApplicationArguments args) {
        String used = seeds.seed(password);
        if (password.isBlank()) {
            System.out.println("Generated demo password (shown once): " + used);
        }
    }
}
