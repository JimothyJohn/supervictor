/*
 * The three C library functions mbedtls references that the ESP32-P4 link
 * has no definition for: esp-rom-sys maps strchr/strstr from ROM on the other
 * chips (ld/<chip>/rom/additional.ld) but not on the P4, and puts normally
 * comes with the radio blob's libprintf, which a P4 build never links.
 * Plain portable implementations; _putchar is the console backend in
 * src/network/ethernet_p4.rs.
 */
#include <stddef.h>

extern void _putchar(char c);

char *strchr(const char *s, int c)
{
    const char ch = (char)c;
    for (;; s++) {
        if (*s == ch) {
            return (char *)s;
        }
        if (*s == '\0') {
            return NULL;
        }
    }
}

char *strstr(const char *haystack, const char *needle)
{
    if (*needle == '\0') {
        return (char *)haystack;
    }
    for (; *haystack != '\0'; haystack++) {
        const char *h = haystack;
        const char *n = needle;
        while (*n != '\0' && *h == *n) {
            h++;
            n++;
        }
        if (*n == '\0') {
            return (char *)haystack;
        }
    }
    return NULL;
}

int puts(const char *s)
{
    while (*s != '\0') {
        _putchar(*s++);
    }
    _putchar('\n');
    return 0;
}
