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

    /** The row lock is taken by this statement itself; entity refresh alone cannot be relied on to lock. */
    @Lock(LockModeType.PESSIMISTIC_WRITE)
    @Query("select o from StoreOrder o where o.id = :id")
    Optional<StoreOrder> lockById(@Param("id") Long id);
}
