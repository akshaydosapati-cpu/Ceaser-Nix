from ceaser_nix.env import get
from ceaser_nix import paths


def test_ceaser_environment_value_wins_and_legacy_prefix_falls_back():
    assert get("CEASER_NIX_OPTION", environ={"FREEFALL_OPTION": "old"}) == "old"
    assert get("CEASER_NIX_OPTION", environ={"FREEFALL_OPTION": "old", "CEASER_NIX_OPTION": "new"}) == "new"
    assert get("CEASER_NIX_OPTION", environ={"FREEFALL_OPTION": "old", "CEASER_NIX_OPTION": ""}) == ""


def test_existing_legacy_data_dir_is_used_without_moving_it(tmp_path, monkeypatch):
    home = tmp_path / "home"
    home.mkdir()
    legacy = home / ".freefall"
    legacy.mkdir()
    marker = legacy / "user-data.json"
    marker.write_text("preserve", encoding="utf-8")
    monkeypatch.setattr(paths.Path, "home", lambda: home)
    monkeypatch.setattr(paths.sys, "platform", "linux")
    monkeypatch.setenv("XDG_DATA_HOME", str(tmp_path / "xdg"))

    assert paths.product_data_dir() == legacy
    assert marker.read_text(encoding="utf-8") == "preserve"
    assert not (tmp_path / "xdg" / "ceaser-nix").exists()
