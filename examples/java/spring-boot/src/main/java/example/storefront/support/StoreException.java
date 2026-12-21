package example.storefront.support;

/** A rejected business rule; {@code field} names the form field at fault, or is null for the whole request. */
public class StoreException extends RuntimeException {
    private final String field;

    public StoreException(String message, String field) {
        super(message);
        this.field = field;
    }

    public StoreException(String message) {
        this(message, null);
    }

    public String getField() {
        return field;
    }
}
