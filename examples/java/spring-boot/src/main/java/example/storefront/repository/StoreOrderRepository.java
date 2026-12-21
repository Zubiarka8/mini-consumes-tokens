package example.storefront.repository;

import example.storefront.domain.*;
import java.util.*;
import org.springframework.data.jpa.repository.*;
import org.springframework.data.domain.*;
import org.springframework.data.repository.query.Param;
import jakarta.persistence.LockModeType;

public interface StoreOrderRepository extends JpaRepository<StoreOrder, Long> {
    Optional<StoreOrder> findByIdempotencyKey(String key);
    List<StoreOrder> findByUserOrderByIdDesc(User user);
    List<StoreOrder> findAllByOrderByIdDesc();
}
