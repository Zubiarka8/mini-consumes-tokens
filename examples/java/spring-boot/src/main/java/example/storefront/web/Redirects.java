package example.storefront.web;

import jakarta.servlet.http.HttpServletRequest;
import java.net.URI;

public final class Redirects {
    private Redirects() {}

    /**
     * Back to the page the form was on. Only a same-host, single-slash local path is kept; anything else
     * (another host, a scheme-relative or backslash path) falls back, so a Referer cannot send users off-site.
     */
    public static String back(HttpServletRequest request, String fallback) {
        String referer = request.getHeader("Referer");
        if (referer == null) {
            return "redirect:" + fallback;
        }
        try {
            URI uri = URI.create(referer);
            if (uri.getHost() != null && !uri.getHost().equalsIgnoreCase(request.getServerName())) {
                return "redirect:" + fallback;
            }
            String path = uri.getRawPath() == null || uri.getRawPath().isEmpty() ? "/" : uri.getRawPath();
            if (!path.startsWith("/") || path.startsWith("//") || path.contains("\\")) {
                return "redirect:" + fallback;
            }
            return "redirect:" + path + (uri.getRawQuery() == null ? "" : "?" + uri.getRawQuery());
        } catch (IllegalArgumentException e) {
            return "redirect:" + fallback;
        }
    }
}
