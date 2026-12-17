import asyncio
import sys

from faststream.nats import NatsBroker

from retwitch import settings
from requeue.sender.sender import NatsSender


def usage() -> None:
    print(f'{sys.argv[0]} "<message to twitch queue>"')


async def main() -> None:
    if len(sys.argv) != 1 + 1:
        usage()
        sys.exit(1)

    mssg = sys.argv[1]
    broker = NatsBroker(settings.NATS_URL)

    sender = NatsSender(subject_name=settings.TWITCH_OUT_SUBJECT, broker=broker)
    await sender.send_message(mssg)


if __name__ == '__main__':
    asyncio.run(main())
