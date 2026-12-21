package example.storefront.web;

import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.NotNull;
import jakarta.validation.constraints.Pattern;
import jakarta.validation.constraints.Size;

/** Form payloads. The messages match the browser rules in static/js/store.js. */
public final class Forms {
    public static final String EMAIL = "^[^@\\s]+@[^@\\s]+\\.[A-Za-z]{2,}$";
    public static final String EMAIL_MESSAGE = "Enter a valid email address, like name@example.com.";
    public static final String PASSWORD_MESSAGE = "Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.";

    private Forms() {}

    public record Register(
            @NotBlank(message = "Enter your name.") @Size(max = 80, message = "Use at most 80 characters.") String name,
            @Pattern(regexp = EMAIL, message = EMAIL_MESSAGE) @Size(max = 254, message = EMAIL_MESSAGE) String email,
            @Pattern(regexp = "[0-9]{8,64}", message = PASSWORD_MESSAGE) String password,
            String confirm) {}

    public record Login(
            @Pattern(regexp = EMAIL, message = EMAIL_MESSAGE) String email,
            @NotBlank(message = "Enter your password.") String password) {}

    public record Address(
            @NotBlank(message = "Enter the street address.") @Size(max = 120, message = "Use at most 120 characters.") String line1,
            @NotBlank(message = "Enter the city.") @Size(max = 80, message = "Use at most 80 characters.") String city,
            @Pattern(regexp = "[A-Za-z0-9 -]{3,12}", message = "Enter a postal code of 3 to 12 letters or digits.") String postalCode) {}

    public record Checkout(
            @NotNull(message = "Choose a delivery address.") Long addressId,
            @Pattern(regexp = "^[0-9]{4}( ?[0-9]{4}){3}$", message = "Enter a 16-digit card number.") String card,
            String couponCode,
            @NotBlank String key) {}

    public record Join(
            @NotBlank(message = "Choose a membership plan.") String planCode,
            @Pattern(regexp = "^[0-9]{4}( ?[0-9]{4}){3}$", message = "Enter a 16-digit card number.") String card) {}
}
