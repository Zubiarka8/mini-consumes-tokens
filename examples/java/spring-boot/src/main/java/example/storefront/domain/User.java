package example.storefront.domain;

import jakarta.persistence.*;
import java.time.LocalDateTime;
import java.util.ArrayList;
import java.util.List;
import lombok.Getter;
import lombok.NoArgsConstructor;
import lombok.Setter;

@Entity
@Table(name = "users")
@Getter
@Setter
@NoArgsConstructor
public class User {
    @Id
    @GeneratedValue(strategy = GenerationType.IDENTITY)
    private Long id;
    private String email;
    private String name;
    private String passwordHash;
    @Enumerated(EnumType.STRING)
    private Role role = Role.CUSTOMER;
    @ManyToOne
    @JoinColumn(name = "plan_id")
    private MembershipPlan plan;

    public boolean isMember() {
        return plan != null;
    }

    public boolean isStaff() {
        return role == Role.SUPPORT || role == Role.MANAGER;
    }
}
