"""Servidor gRPC de Python (grpcio sin tocar) para que lo llame el wasm.

Ronda 3 de la interop: `echo_client.wasm` -> grpcio real. El cliente wasm
manda nombre="hola" y comprueba que le vuelve "eco: hola". Ver README.md.
"""

from concurrent import futures

import grpc

import eco_pb2
import eco_pb2_grpc


class Eco(eco_pb2_grpc.EcoServicer):
    def Invoca(self, peticion, contexto):
        print("peticion:", peticion.nombre, flush=True)
        return eco_pb2.Resultado(nombre=f"eco: {peticion.nombre}")


def main():
    servidor = grpc.server(futures.ThreadPoolExecutor(max_workers=2))
    eco_pb2_grpc.add_EcoServicer_to_server(Eco(), servidor)
    servidor.add_insecure_port("127.0.0.1:9100")
    servidor.start()
    print("servidor grpcio escuchando en 127.0.0.1:9100", flush=True)
    servidor.wait_for_termination()


if __name__ == "__main__":
    main()
