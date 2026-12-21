package example.storefront.domain;

import jakarta.persistence.*;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.List;
import lombok.Getter;
import lombok.NoArgsConstructor;
import lombok.Setter;

@Entity
@Table(name = "order_lines")
@Getter
@Setter
@NoArgsConstructor
public class OrderLine {
    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;
    @ManyToOne(optional = false)
    private StoreOrder order;
    @ManyToOne(optional = false)
    private Product product;
    private String productName;
    private long unitPriceCents;
    private int quantity;
    private int returnedQuantity;

    public int getReturnable() {
        return quantity - returnedQuantity;
    }
}
