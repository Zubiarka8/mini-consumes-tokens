package example.storefront.repository;

import example.storefront.domain.*;
import java.util.*;
import org.springframework.data.jpa.repository.*;
import org.springframework.data.domain.*;
import org.springframework.data.repository.query.Param;
import jakarta.persistence.LockModeType;

public interface FavoriteRepository extends JpaRepository<Favorite, Long> {
    List<Favorite> findByUserOrderById(User user);
    Optional<Favorite> findByUserAndProduct(User user, Product product);
}
