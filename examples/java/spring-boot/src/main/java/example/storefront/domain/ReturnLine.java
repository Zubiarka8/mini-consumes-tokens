package example.storefront.domain;

import jakarta.persistence.*;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.List;
import lombok.Getter;
import lombok.NoArgsConstructor;
import lombok.Setter;

@Entity
@Table(name = "return_lines")
@Getter
@Setter
@NoArgsConstructor
public class ReturnLine {
    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;
    @ManyToOne(optional = false)
    private ReturnRequest request;
    @ManyToOne(optional = false)
    private OrderLine orderLine;
    private int quantity;
}
