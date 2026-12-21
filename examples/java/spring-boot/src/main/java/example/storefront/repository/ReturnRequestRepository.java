package example.storefront.repository;

import example.storefront.domain.*;
import java.util.*;
import org.springframework.data.jpa.repository.*;
import org.springframework.data.domain.*;
import org.springframework.data.repository.query.Param;
import jakarta.persistence.LockModeType;

public interface ReturnRequestRepository extends JpaRepository<ReturnRequest, Long> {
    List<ReturnRequest> findByStatusOrderById(ReturnStatus status);
    List<ReturnRequest> findByOrderOrderById(StoreOrder order);
}
