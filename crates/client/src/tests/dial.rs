use crate::dial::Address;

fn read(text: &str) -> Option<(String, u16, bool)> {
    Address::read(text).map(|address| (address.host, address.port, address.tls))
}

#[test]
fn a_name_is_reached_over_tls_and_a_number_is_not() {
    let at = |host: &str, port, tls| Some((host.to_string(), port, tls));
    assert_eq!(
        read("barrow.example.com"),
        at("barrow.example.com", 443, true)
    );
    assert_eq!(
        read(" barrow.example.com:7070 "),
        at("barrow.example.com", 7070, true)
    );
    assert_eq!(read("plain://attic"), at("attic", 7070, false));
    assert_eq!(read("plain://attic:9000"), at("attic", 9000, false));
    assert_eq!(read("127.0.0.1:7171"), at("127.0.0.1", 7171, false));
    assert_eq!(read("192.168.1.4"), at("192.168.1.4", 7070, false));
    assert_eq!(read("localhost"), at("localhost", 7070, false));
    assert_eq!(read("::1"), at("::1", 7070, false));
    assert_eq!(read("[::1]:7171"), at("::1", 7171, false));
}

#[test]
fn what_is_not_an_address_is_refused() {
    for text in [
        "",
        "  ",
        ":7070",
        "a b",
        "host:port",
        "host:99999",
        "http://x.com/y",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}
