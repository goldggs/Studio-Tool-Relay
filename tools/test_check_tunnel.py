import copy
import unittest
import urllib.request
from check_tunnel import NoRedirect, validate


class ConnectionValidation(unittest.TestCase):
    def setUp(self):
        self.data = {
            "kind": "synthetic_only_tunnel_connection", "studio_access": False,
            "url": "https://fixture-only.trycloudflare.com/probe", "bearer_token": "a" * 64,
            "expires_unix_seconds": 1100,
            "expected_response": {"probe": "studio-tool-relay-synthetic-only", "nonce": "b" * 64}}

    def test_valid_connection_and_expiry(self):
        self.assertEqual(validate(self.data, 1000), self.data)
        with self.assertRaises(ValueError):
            validate(self.data, 1200)
        self.assertEqual(validate(self.data, 1200, stopped=True), self.data)

    def test_never_accept_real_api_or_other_hosts(self):
        for url in ["http://fixture.trycloudflare.com/probe", "https://evil.example/probe",
                    "https://fixture.trycloudflare.com.evil.example/probe",
                    "https://fixture.trycloudflare.com/v1/requests",
                    "https://user:password@fixture.trycloudflare.com/probe"]:
            data = copy.deepcopy(self.data)
            data["url"] = url
            with self.assertRaises(ValueError):
                validate(data, 1000)
        data = copy.deepcopy(self.data)
        data["studio_access"] = True
        with self.assertRaises(ValueError):
            validate(data, 1000)

    def test_redirects_are_not_followed_with_credentials(self):
        request = urllib.request.Request(self.data["url"], headers={"Authorization": "Bearer fixture"})
        self.assertIsNone(NoRedirect().redirect_request(request, None, 302, "Found", {}, "https://evil.example"))


if __name__ == "__main__":
    unittest.main()
