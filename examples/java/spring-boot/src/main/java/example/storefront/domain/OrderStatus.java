package example.storefront.domain;

import java.util.List;

/** Shipment lifecycle: PENDING, PACKED, IN_TRANSIT, DELIVERED, or CANCELLED before dispatch. */
public enum OrderStatus {
    PENDING("Pending"), PACKED("Packed"), IN_TRANSIT("In transit"), DELIVERED("Delivered"), CANCELLED("Cancelled");

    private final String label;

    OrderStatus(String label) {
        this.label = label;
    }

    public String getLabel() {
        return label;
    }

    /** The one status a shipment may move to, or null when it is final. */
    public OrderStatus next() {
        return switch (this) {
            case PENDING -> PACKED;
            case PACKED -> IN_TRANSIT;
            case IN_TRANSIT -> DELIVERED;
            default -> null;
        };
    }

    public boolean cancellable() {
        return this == PENDING || this == PACKED;
    }

    public static List<OrderStatus> all() {
        return List.of(values());
    }
}
