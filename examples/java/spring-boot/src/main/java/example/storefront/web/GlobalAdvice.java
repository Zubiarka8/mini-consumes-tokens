package example.storefront.web;

import example.storefront.domain.User;
import example.storefront.service.CartService;
import example.storefront.support.StoreException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.util.List;
import java.util.Map;
import lombok.RequiredArgsConstructor;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.ControllerAdvice;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

@ControllerAdvice
@RequiredArgsConstructor
public class GlobalAdvice {
    private final CurrentUser currentUser;
    private final CartService cart;

    @ModelAttribute("currentUser")
    User user() {
        return currentUser.get();
    }

    @ModelAttribute("cartCount")
    int cartCount() {
        return cart.count(currentUser.get());
    }

    /** A rejected rule writes nothing: JSON clients get a structured 422, browsers go back with the message. */
    @ExceptionHandler(StoreException.class)
    Object rejected(StoreException e, HttpServletRequest request, RedirectAttributes redirect) {
        String accept = request.getHeader("Accept");
        if (accept != null && accept.contains("application/json")) {
            return ResponseEntity.status(HttpStatus.UNPROCESSABLE_ENTITY)
                    .body(Map.of("message", e.getMessage(), "errors", e.getField() == null ? Map.of() : Map.of(e.getField(), List.of(e.getMessage()))));
        }
        redirect.addFlashAttribute("error", e.getMessage());
        return Redirects.back(request, "/");
    }
}
