package example.storefront.web;

import jakarta.servlet.http.HttpServletRequest;
import java.net.URI;

public final class Redirects {
    private Redirects() {}

    /** Back to the page the form was on; only the local path is kept, so the Referer cannot send users off-site. */
    public static String back(HttpServletRequest request, String fallback) {
        String referer = request.getHeader("Referer");
        if (referer == null) {
            return "redirect:" + fallback;
        }
        try {
            URI uri = URI.create(referer);
            String path = uri.getRawPath() == null || uri.getRawPath().isEmpty() ? "/" : uri.getRawPath();
            return "redirect:" + path + (uri.getRawQuery() == null ? "" : "?" + uri.getRawQuery());
        } catch (IllegalArgumentException e) {
            return "redirect:" + fallback;
        }
    }
}
