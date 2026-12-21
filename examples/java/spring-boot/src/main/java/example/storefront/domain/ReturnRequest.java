package example.storefront.domain;

import jakarta.persistence.*;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.List;
import lombok.Getter;
import lombok.NoArgsConstructor;
import lombok.Setter;

@Entity
@Table(name = "return_requests")
@Getter
@Setter
@NoArgsConstructor
public class ReturnRequest {
    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;
    @ManyToOne(optional = false)
    private StoreOrder order;
    @Enumerated(EnumType.STRING)
    private ReturnStatus status = ReturnStatus.REQUESTED;
    private long refundCents;
    private LocalDateTime createdAt = LocalDateTime.now();
    @OneToMany(mappedBy = "request", cascade = CascadeType.ALL)
    private List<ReturnLine> lines = new ArrayList<>();
}
