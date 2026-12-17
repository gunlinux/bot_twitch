import importlib
from unittest.mock import AsyncMock

import pytest

from retwitch.models.events import EventType, RetwitchEvent


def test_settings_required_nats_url(monkeypatch):
    monkeypatch.setenv('NATS_URL', 'nats://test:4222')
    settings = importlib.import_module('retwitch.settings')

    importlib.reload(settings)
    assert settings.NATS_URL == 'nats://test:4222'
    assert settings.TWITCH_EVENTS_STREAM == 'TWITCH_EVENTS'
    assert settings.TWITCH_EVENTS_SUBJECT == 'twitch.events'
    assert settings.TWITCH_EVENTS_CONSUMER == 'twitch-worker'
    assert settings.TWITCH_OUT_STREAM == 'TWITCH_OUT'
    assert settings.TWITCH_OUT_SUBJECT == 'twitch.out'
    assert settings.TWITCH_OUT_CONSUMER == 'twitch-sender'
    assert settings.LOCAL_EVENTS_CONSUMER == 'local-client'

    monkeypatch.delenv('NATS_URL')
    try:
        with pytest.raises(RuntimeError, match='NATS_URL'):
            importlib.reload(settings)
    finally:
        monkeypatch.setenv('NATS_URL', 'nats://test:4222')
        importlib.reload(settings)


@pytest.mark.asyncio
async def test_getter_process_publishes_twitch_event(monkeypatch):
    monkeypatch.setenv('NATS_URL', 'nats://test:4222')
    settings = importlib.import_module('retwitch.settings')

    importlib.reload(settings)
    getter = importlib.import_module('retwitch_getter')

    publisher = AsyncMock()
    process = await getter.init_process(publisher)
    event = RetwitchEvent(
        event_type=EventType.CHANNEL_FOLLOW,
        user_id='u1',
        user_login='viewer',
        user_name='Viewer',
        event={},
    )

    await process(event)

    publisher.publish.assert_awaited_once()
    payload = publisher.publish.call_args.args[0]
    assert payload.event == 'CHANNEL_FOLLOW'
    assert payload.data.user_name == 'Viewer'
