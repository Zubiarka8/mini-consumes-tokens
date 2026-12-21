package example.storefront.domain;

import jakarta.persistence.*;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.List;
import lombok.Getter;
import lombok.NoArgsConstructor;
import lombok.Setter;

@Entity
@Table(name = "coupons")
@Getter
@Setter
@NoArgsConstructor
public class Coupon {
    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;
    private String code;
    @Enumerated(EnumType.STRING)
    private CouponKind kind;
    @Column(name = "coupon_value")
    private int value;
    private long minSubtotalCents;
    private boolean membersOnly;
    private LocalDateTime validFrom;
    private LocalDateTime validUntil;
    private Integer maxRedemptions;
    private int redemptions;
}
