import { useContext } from "react";
import { ServiceContext } from "../contexts/ServiceContext";
import type { Services } from "../contexts/ServiceContext";

export function useServices(): Services {
    const services = useContext(ServiceContext);
    if (!services) {
        throw new Error("ServiceProvider is missing.");
    }
    return services;
}
