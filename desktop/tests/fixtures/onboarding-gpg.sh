#!/bin/sh
# Keep the executable read-only during parallel tests: a fork can inherit an
# open writer to a generated script and cause another test's exec to fail.
case " $* " in
    *" --list-secret-keys "*)
        printf '%s\n' 'sec:u:' 'fpr:::::::::0123456789ABCDEF0123456789ABCDEF01234567:' \
            'uid:u::::::::Alice <alice@example.com>:'
        exit 0 ;;
    *" --list-keys "*) exit 0 ;;
    *" --detach-sign "*)
        IFS= read -r recipient || exit 1
        [ "$recipient" = "alice@example.com" ] || exit 1
        if IFS= read -r extra; then exit 1; fi
        case " $* " in
            *" --default-key TEST-FINGERPRINT "*) printf signature; exit 0 ;;
        esac
        ;;
esac
exit 1
