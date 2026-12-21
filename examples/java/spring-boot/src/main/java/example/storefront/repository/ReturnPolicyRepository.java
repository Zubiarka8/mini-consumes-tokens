package example.storefront.repository;

import example.storefront.domain.*;
import java.util.*;
import org.springframework.data.jpa.repository.*;
import org.springframework.data.domain.*;
import org.springframework.data.repository.query.Param;
import jakarta.persistence.LockModeType;

public interface ReturnPolicyRepository extends JpaRepository<ReturnPolicy, Long> {
    Optional<ReturnPolicy> findByVersion(int version);
    Optional<ReturnPolicy> findByActiveTrue();
}
