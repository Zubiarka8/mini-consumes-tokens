package example.storefront.repository;

import example.storefront.domain.*;
import java.util.*;
import org.springframework.data.jpa.repository.*;
import org.springframework.data.domain.*;
import org.springframework.data.repository.query.Param;
import jakarta.persistence.LockModeType;

public interface ProductRepository extends JpaRepository<Product, Long> {
    Optional<Product> findBySlug(String slug);

    @Query("select p from Product p where (lower(p.name) like :q or lower(p.description) like :q)"
            + " and (:category = '' or p.category.slug = :category) and (:inStock = false or p.stock > 0)")
    Page<Product> search(@Param("q") String q, @Param("category") String category, @Param("inStock") boolean inStock, Pageable pageable);

    /** Locks the rows in id order so concurrent checkouts always acquire them in the same sequence. */
    @Lock(LockModeType.PESSIMISTIC_WRITE)
    @Query("select p from Product p where p.id in :ids order by p.id")
    List<Product> lockAll(@Param("ids") Collection<Long> ids);
}
