package example.storefront.repository;

import example.storefront.domain.*;
import java.util.*;
import org.springframework.data.jpa.repository.*;
import org.springframework.data.domain.*;
import org.springframework.data.repository.query.Param;
import jakarta.persistence.LockModeType;

public interface CouponUseRepository extends JpaRepository<CouponUse, Long> {
    boolean existsByCouponAndUser(Coupon coupon, User user);
}
