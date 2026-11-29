import type { ReactNode } from "react";
import { ServiceContext } from "./ServiceContext";
import type { Services } from "./ServiceContext";

type ServiceProviderProps = {
    services: Services;
    children: ReactNode;
};

export function ServiceProvider({ services, children }: ServiceProviderProps) {
    return <ServiceContext.Provider value={services}>{children}</ServiceContext.Provider>;
}
