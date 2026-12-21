package example.storefront.domain;

import jakarta.persistence.*;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.List;
import lombok.Getter;
import lombok.NoArgsConstructor;
import lombok.Setter;

@Entity
@Table(name = "orders")
@Getter
@Setter
@NoArgsConstructor
public class StoreOrder {
    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;
    @ManyToOne(optional = false)
    private User user;
    private String idempotencyKey;
    @Enumerated(EnumType.STRING)
    private OrderStatus status = OrderStatus.PENDING;
    private long subtotalCents;
    private long discountCents;
    private long shippingCents;
    private long totalCents;
    private String couponCode;
    private int policyVersion;
    private LocalDateTime placedAt = LocalDateTime.now();
    private LocalDateTime deliveredAt;
    private String shipTo;
    private String trackingNumber;
    private long refundedCents;
    @OneToMany(mappedBy = "order", cascade = CascadeType.ALL)
    private List<OrderLine> lines = new ArrayList<>();
    @OneToMany(mappedBy = "order", cascade = CascadeType.ALL)
    @OrderBy("id")
    private List<TrackingEvent> events = new ArrayList<>();
}
